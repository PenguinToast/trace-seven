# Hosting Trace Seven securely

The default game is for one trusted computer. Keep port 4310 and PostgreSQL off the internet. For remote play, use a dedicated, patched server and a separate database. Treat the proxy, other processes on the host, and the database operator as trusted. Do not run a public copy under a developer account or on a machine with work credentials.

## Deployment

1. Build a clean release with supported, patched Rust and browser build tools. Keep the reference tests on patched Node and Bun versions. In `game/`, run `npm ci --ignore-scripts`, `npm audit`, `npm run check`, `npm run build`, then `npm test` against a disposable database. Run the [release checks](deploy/README.md) on the packaged Rust server. For Trace Seven production, use the Dockerfile's `runtime` target. The protected job checks the raw CI media manifest against `media-manifest.sha256` in the digest-pinned image and verifies the public R2 assets before deploying. The runtime omits the full media manifest. Its read-only `media-redirects.sqlite` maps approved public paths to SHA-256 digests. Query it only after request validation and rate limits, and redirect only to same-origin fingerprinted URLs. Keep deployment manifests and candidate records in the separate private bucket. Only approved public assets belong under the CDN path. Keep R2 credentials off the game pods. Local and packed servers require the JSON manifest and approved media. Leave saves, dumps, unused recordings, development tools, secrets and Git metadata out of the release.
2. Use a dedicated PostgreSQL database. The [database client](rust/database/src/config/endpoint.rs) supports a local Unix socket, loopback or a managed service resolving only to private addresses. PostgreSQL traffic uses no TLS. Keep it on a trusted, isolated network or use a protected local proxy. The client rejects requests for unsupported TLS modes. Follow the [owner and runtime setup](#database-permissions) below and store credentials and database files outside the release tree.
3. For a standalone host, use the [Linux service example](deploy/netrunner.service) with a dedicated OS user named `netrunner`, peer authentication to PostgreSQL, and no inherited API keys, SSH agent or cloud credentials. Install the root-owned release binary at `/usr/local/bin/trace7-server`. Adjust both `ExecStart` and `ExecPaths` if it lives elsewhere. The example permits only loopback IP traffic. For email, Google sign-in or Web Push, arrange a restricted egress path and [allow only the required destinations](#player-and-service-limits) at the firewall.
4. Set `PUBLIC_ORIGIN` to the exact HTTPS origin, for example `https://table.example.org`, without a path or trailing slash. Use the [nginx example](deploy/nginx.conf) inside the proxy’s HTTP configuration. Replace the domain and certificate paths. To serve the same game at additional names, list their exact HTTPS origins in `PUBLIC_ORIGIN_ALIASES`, separated by commas. Configure the proxy and certificate for each name and forward the browser’s original Host. Enable certificate renewal. The app sends one year of HSTS on each public hostname.
5. Expose only the TLS listener. Keep the game server on loopback. The proxy must preserve the external Host and browser Origin, handle [WebSocket upgrades](https://nginx.org/en/docs/http/websocket.html), and **overwrite** `X-Real-IP` with the actual peer IP and `X-Forwarded-Proto` with the actual scheme. The example assumes a single directly connected proxy. Revisit the trust and rate-limit configuration before adding a CDN or another hop. Never forward raw TCP to the local game or rewrite an external Host to localhost.
6. Guests can play solo at the public origin. Multiplayer, spectating and bug reports require a session. Their browser holds the credential that lets them return to their seats. Set `PUBLIC_REGISTRATION=1` to let guests create an account for use across browsers. Closing registration still allows guest play and existing account sign-in. To limit who can play on a self-hosted deployment, restrict access at the proxy.
7. From a test browser, verify the hostname, certificate, guest reconnect, registration setting, sign-in, WSS, logout and both players’ privacy. Verify that the backend and database are unreachable directly. Test backups and restoration before admitting players.

### Server runtime

The [production image](deploy/README.md) runs `/usr/local/bin/trace7-server` as UID 1000. Rust handles HTTP, WebSockets and gameplay in one process. Node builds the browser. The historical TypeScript server runs only in [independent reference tests](deploy/README.md) on disposable databases. Keep production credentials and backups out of those tests. Neither Node nor Bun ships in the runtime. Keep the container non-root with a read-only filesystem, dropped capabilities and CPU and memory limits. Load configuration through the process environment. Never mount the schema owner's credentials into the game container.

On a standalone host, [systemd](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html) restricts filesystem access and execution. The unit exposes only the release tree under `/srv`, hides common data directories and permits execution from the game binary and system library directories. Files elsewhere may still be readable by the service account. Check the loader and library paths on your distribution, including SQLite. Verify the installed unit with `systemd-analyze verify netrunner.service` and check isolation and startup on the target kernel.

The [WebSocket receiver](rust/server/src/ws/wire.rs) caps both incoming frames and complete messages at 64 KiB. The server checks origins, limits bursts of new connections, and bounds pending handshakes, queued messages and buffered sends. Message budgets take effect after reassembly. Monitor CPU, memory, disconnects and move latency.

### Database permissions

Create a dedicated database, a schema owner and a separate runtime login. Run the [owner initializer](rust/database/src/bin/trace7-init.rs) with `/usr/local/bin/trace7-init` and no arguments. Supply the owner's `DATABASE_URL` and the existing runtime login name in `GAME_RUNTIME_ROLE` for this process only. Leave `PUBLIC_ORIGIN` unset on the initializer. The [standalone service example](deploy/netrunner.service) uses `netrunner` for both the database name and the runtime login.

On a fresh **dedicated** database with those names, the owner can restrict the default access before initialization. Confirm the database and the owner’s access first. Do not apply these changes to a shared database.

```sql
REVOKE ALL ON DATABASE netrunner FROM PUBLIC;
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
```

After a restore, check the [migration ledger](rust/database/sql/ledger.tsv) against the backup before choosing a binary. Use the matching initializer to recheck grants after restoration or role changes. The [grant checks](rust/database/sql/grants.sql) and [owner statements](rust/database/src/native/schema/managed.rs) cover database connection, schema usage, individual tables, columns and functions, including puzzle statistics and push notifications. Keep the ledger, official puzzle catalog, signing key and `archived_matches` view read-only for the game. On `native_archives` it can select records and update only `claimed_name`, `abandoned` and `replay_links`. The runtime needs no ownership or DDL. Use its own `DATABASE_URL` to start the game. Set `GAME_MULTI_ACTIVE=1` for replicas running against the same primary.

Review [role memberships](https://www.postgresql.org/docs/current/predefined-roles.html) and inherited grants. The [dedicated role check](rust/database/sql/check_role.sql) rejects administrative rights, ownership, CREATE and excess privileges on protected objects, including through roles the login could assume. It runs before schema changes and again after applying new migrations. A failure can leave committed work from an online migration. Resolve the cause and rerun the initializer. Do not grant the serving login broader privileges to bypass a startup error. Public mode also refuses root on Unix and checks for privileged database roles at connection time.

## Player and service limits

Trace Seven supports verified-email signup and direct Google sign-in. Forwarded identity headers cannot authenticate players. Keep stripping them at the public proxy.

Access-bound cookies stop working when upgrading a self-hosted installation that used Cloudflare Access for sign-in. Existing password and direct Google sessions retain their cookie format. Have players set a password before upgrading if they cannot use the Gmail sign-in below. Confirm that stored account addresses are verified before enabling Google sign-in on an imported database.

Each game pod accepts HTTP and WebSockets from its own loopback proxy. Replicas coordinate through the private PostgreSQL Service. Keep the runtime database role separate from the schema owner used by the init container. In the public cluster, allow the push, mail and Google destinations below through the egress policy.

Web Push needs HTTPS on port 443 to `web.push.apple.com`, `fcm.googleapis.com` and `updates.push.services.mozilla.com`. Allow those exact names through the CONNECT and SNI filters. The game validates the destination and encryption keys and refuses redirects. The push service receives an encrypted message with a generic join notice and an opaque return token. The token only selects a room already in the signed-in player’s own tables. It carries no seat or viewing invitation. The notification worker handles delivery and taps without intercepting or caching game requests.

Online migration 21 adds the application signing key, per-session device subscriptions and a short-lived delivery queue. Replicas share a VAPID key generated on first startup. Keep it and the subscription endpoints and keys private, including in backups. Replacing the signing key requires players to subscribe again. Opt-out or session deletion cancels pending deliveries. There’s no external provider account or separate signing secret to configure. Only a successful seat claim queues a notice. Sending happens after commit and checks that both players are still seated.

Delivery is best effort. A device gets at most four notices per room in five minutes, with at most one for the same opponent. A provider response of 404 or 410 removes the subscription. Temporary provider rejections get up to two retries. An ambiguous timeout is never retried because the device may already have rung. Signing out cannot recall a notice already sent.

After enabling outbound access, verify delivery on a phone using a test account. Enable alerts, create a public room, close the app and confirm from another account that the host appears as **Mobile**. Take the vacant seat and tap the resulting alert on the phone. Repeat with an invite-only room and check that the notification reveals no invite. Disable alerts and confirm a new join produces no phone notification.

Email verification uses one delivery provider per deployment. Set `EMAIL_FROM` to the verified sender and keep credentials in the runtime Secret.

- **Resend** is the default when `RESEND_API_KEY` and `EMAIL_FROM` are set. Use a sending key scoped to the sender domain. The game sends plain text through `api.resend.com`. With neither variable set and no provider selected, email verification stays disabled. [Resend sending API](https://resend.com/docs/api-reference/emails/send-email)
- **Amazon SES** requires `EMAIL_PROVIDER=ses`, `SES_REGION=us-west-2`, `SES_ACCESS_KEY_ID`, `SES_SECRET_ACCESS_KEY` and `EMAIL_FROM`. `SES_SESSION_TOKEN` can accompany temporary credentials. Set `SES_CONFIGURATION_SET` if the identity has no default and the deployment needs a configuration set for delivery events. The game signs one HTTPS request to `email.us-west-2.amazonaws.com` through the existing egress proxy. Restrict the sending principal to `ses:SendEmail` for the verified sender identity and any configured sending set, with an exact From-address condition. The game has no need for SMTP, IAM administration or a route into the home network. Confirm production access and test SES delivery before switching a live installation. A failed send never automatically contacts the other provider. [SES sending API](https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_SendEmail.html) · [SES access control](https://docs.aws.amazon.com/ses/latest/dg/control-user-access.html)

A verification link lasts 30 minutes, carries a random 256-bit token in its URL fragment, and requires an explicit form submission to redeem. PostgreSQL stores its digest and consumes it in the transaction that creates or links the account. An address already in use receives a sign-in reminder. Requests for both new and existing addresses return the same acknowledgement. Email rate limits apply by sender IP, destination address and across the service.

For direct Google sign-in, configure `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, and an independent `GOOGLE_COOKIE_SECRET` shared by all replicas. Use a 32-byte random base64url cookie secret. Register `/api/account/google/callback` as an exact redirect URI on each configured public origin. The callback and verification email link use the address where the player started sign-in. The game exchanges authorization codes at `oauth2.googleapis.com` and fetches signing keys from `www.googleapis.com`. It verifies the ID token, issuer, audience, expiry, nonce and verified-email claim, and pins the stable Google subject on first successful use. An existing Google ID takes precedence over an email match and cannot be replaced by another ID during sign-in. A player without a password can set one or renew a recovery key within five minutes of a provider sign-in. [Google identity guidance](https://developers.google.com/identity/gsi/web/guides/verify-google-id-token)

For an unlinked player account, a verified `@gmail.com` address can establish the first link without a password. [Gmail names are never reassigned](https://support.google.com/accounts/answer/19870). Match the whole address after lowercasing, including dots and any suffix. Google Workspace, other domains and admins require the game password for the first link. Third-party mailboxes outside Workspace also require fresh email verification. The server rechecks the account and link requirements under the account lock before redeeming the one-use Google proof.

**Lost Google access.** Recovery clears the Google ID, but a matching Gmail address can link again. Losing control of Gmail therefore requires operator help. The recovery form links to the [game’s Discord invite](ui/DiscordLink.tsx). Keep credentials and proof of ownership out of public channels. There is no self-service email change. Verify ownership independently of the disputed mailbox, then verify a replacement address that is not in use. Preserve the account owner and game history. In an operator transaction, take the [exclusive account lock](rust/server/src/native/account.rs), replace the email, clear the Google ID, revoke all sessions and notify the account channel as for sign-out. If credentials may be compromised, invalidate the password and rotate the recovery key too. Deliver any replacement key privately through a verified channel.

Account creation, password changes and recovery accept passwords of 8–128 Unicode characters after NFC normalization. The server also checks for common passwords and predictable patterns.

- Public login cookies are secure, HTTP-only, same-site and bound to the configured origin. Each browser gets a 90-day game session. A visit or active play renews the same cookie and session up to once a day. Background profile checks and socket reconnects leave the deadline alone. Renewal preserves the original sign-in time for the five-minute credential check. A ninth login retires the session closest to expiry. Changing a password or using recovery revokes other sessions and issues a new recovery key. Recovery also unlinks Google. Players can revoke all Trace Seven sessions from Account settings. Upstream sign-in and consent are separate. Keep the key offline. Older passwords still work. Use unique passphrases, including on older accounts.
- Signed-in players see the title, format, selected identities, status, spectator count and access settings of every waiting or active room. The directory shares only the identity of each selected deck, never its name or card list. A private listing uses a one-way identifier and omits the room code, seats, chat and viewing keys. Only rooms that explicitly allow public spectators include a match ID for other players. The default title includes the host’s display name. The private room code grants access to the waiting room and any open seat. Share it only with the other player. An invite also lets its holder watch public cards if viewing is enabled. [Game administrators](#admin-access) retain access. At game end each player shares their own replay view with their opponent by default. Players can turn this off in Account settings before the game ends. Players need both grants for an omniscient replay.
- Waiting rooms and games in progress share the time of the last seated activity, rounded down to the minute. Spectator messages and private timing preferences do not advance this clock. The directory filters inactive listings in the browser. Private listings omit account presence even when filtering by activity. The server checks seat ownership and dates each visit itself. For a public room with a vacant seat, opening or using a visible app tab renews the room at roughly five-minute intervals. No input details or screen names are sent. The server rechecks that the seat is still open. An idle connected tab or an unexpired phone alert subscription allows 12 hours of lobby visibility without renewing the room. For other waiting rooms the client renews a visible room every five minutes. The [maintenance worker](rust/server/src/native/rooms/activity.rs) checks for waiting rooms idle for 24 hours at startup and on subsequent passes. It skips locked rows, gives undated rooms a full grace period without displaying an activity time, and announces closures across replicas on commit.
- Sign-in, registration and recovery budgets are shared across pods in PostgreSQL for ten minutes. Password attempts use an email and source network together. A verified provider sign-in has an independent network budget. Linking Google for the first time still requires the original password where applicable. Recovery remains limited by email across networks. The rename budget belongs to a verified account. Renames update waiting rooms and live matches, and finished results retain their historical names.
- Guest starts have 5,000 network buckets separate from the 10,000 account buckets. New guest games have a shared limit of 60 per hour per IPv4 address or IPv6 /64, including rematches. Resuming play uses no allowance. Many players on the same network can share an attempt budget. Established game sockets have no configured headcount ceiling per pod, address or player. Handshake throttles, bounded queues and send buffers still protect a busy server. Available capacity depends on the proxy, file descriptors, memory, database and game workload.
- Opening public registration sets no maximum account count. Signup throttling and email verification apply, and verification requires a working mail provider. Public game limits are 128 waiting rooms, 4 waiting rooms per player, 2,000 unexpired matches per player with at most 16 unfinished, 120 cards per deck, and 4,000 revisions per match. A player can still concede at the revision limit. A replay over 32 MiB for a perspective is unavailable. The board and log remain available until the recording expires.
- PostgreSQL uses the capacity of its persistent volume. Monitor filesystem space for game data and PostgreSQL's transaction log in the [storage dashboard](monitoring/README.md). Vacuum can make pages available for reuse inside PostgreSQL before filesystem usage falls.
- Unfinished lessons, campaign games and puzzles expire after 7 days without a move. Skirmish, multiplayer and Heist games expire after 30 days. Guest games and results also have a 30-day lifetime from the last move. Accounts can access finished recordings for 90 days and retain result metadata afterward. Expiry releases both players’ slots immediately, even before cleanup. See [retention](REPLAY.md#retention).
- **Close games** lists only the requesting player’s open games. For guests, the list is limited to their solo games. The notice identifies when the opponent needs to free a slot without revealing their other games. A concession requires the same seat, game and branch, even on the opponent’s turn. It survives intervening moves. After a rewind or a disconnect, [some concessions may still succeed](REPLAY.md#match-limits-and-history).

### Temporary state and rolling upgrades

Open-match deadlines live in `native_matches.data`. Startup and daily sweeps give undated matches a full window from the first successful pass. Existing guest deadlines still apply. See the [open match limits](README.md#open-matches). Expiry blocks access even before the [retention worker](rust/server/src/native/matches/retention.rs) removes guest records or trims account games to result metadata.

The [release ledger](rust/server/src/native/releases.rs) records which build first published each change in `game_release_changes`. The runtime can read and append to both release tables. Preserve both tables together when restoring a database.

Public lobby chat is for signed-in players subscribed to the directory. It is limited to six messages per account and 32 overall in ten seconds. Only the latest 32 messages under 24 hours old are returned. The transient-data sweep removes expired rows. Room chat follows the viewing permissions below.

### Schema 29 and recovery

[Migration 29](rust/database/sql/retire_recordings.sql) takes an exclusive writer lease, sets the minimum runtime to 29 and retires `rooms`, `matches`, `steps`, `decisions` and `puzzle_snapshots` together. The earlier migrations remain in the ledger for upgrades. Do not recreate their tables or triggers on a restored 29 database.

Follow the [offline upgrade procedure](deploy/README.md#upgrade-to-schema-29) for an older installation. If original records or archives exist, use the schema 28 tools to compare the originals with the authenticated copies. Verify an encrypted recovery backup and rehearse the transition on an isolated restore. Fence writers, secure a final recovery point and confirm the verified data still matches. Supply `GAME_VERIFIED_RECORDINGS` only to that single owner initialization. A digest alone cannot prove conversion or recoverability. Keep the pre-upgrade backup. Older binaries cannot reopen a 29 database.

Before restoring service, verify the expected version, minimum and grants. Run `trace7-server --check-saves` and `trace7-server --check-archives` with the restricted runtime login on the managed restore. The latter requires `PUBLIC_ORIGIN` and `GAME_MULTI_ACTIVE=1`. Require successful checks, zero blocked saves and matching archive counts. Test a saved-hand reconnect, seat privacy and a reported position before admitting players. The [archive check](rust/server/src/native/recordings/verify.rs) verifies signatures, retained frames, ancestry and report markers. Once the originals are gone it cannot repeat the source comparison.

### Shared match metadata

`native_rooms`, `native_matches` and `native_steps` hold playable games. The [Rust reader](rust/server/src/native/matches/legacy.rs) serves authorized perspectives from [authenticated historical recordings](rust/server/src/native/recordings.rs). It never reconstructs a missing move or resumes an archived position. Closed rooms stay closed. If a native game has the same ID, its access rules take precedence. An expired or unauthorized seat cannot fall back to the archive.

The `archived_matches` view applies guest signup and abandoned Heist annotations without changing the signed original. The [admin directory](rust/server/src/native/admin/games.sql) and [admission checks](rust/server/src/native/matches/quota.rs) account for historical games alongside native results. Treat search text, summaries and recordings as private. Expiry limits access even when signed archives and encrypted backups retain the bytes.

### Live choices

Replicas read the same key from `choice_signing`. Keep it private and back it up together with accounts, seat ownership, match metadata, frames and archives. Restore the original key from the same recovery point. A new key cannot authenticate existing games and recordings.

The [signed menu](rust/server/src/native/matches/board/keys.rs) binds each choice to the match, branch, head, acting seat and decision. The server signs each legal offer independently of its position in the menu. The client gets an opaque token. The [move handler](rust/server/src/native/matches/plan.rs) checks the current legal offers and their terms before applying a move. Reordering or translating a menu preserves the same choice. A rewind changes the branch and invalidates old tokens. Playback grants no control over a live position.

### Retry ledger

The [retry ledger](rust/server/src/native/receipts.rs) keeps up to 512 recent writes per owner. [Transient cleanup](rust/server/src/native/receipts/cleanup.rs) removes hour-old receipts and expired sessions, verification tokens and attempt counters in batches of 512. The original connection ID signals a retry. It grants no access. The server checks the session, locks the owner’s receipts and rejects any different payload for an existing request ID. It refuses to replay opaque receipts from the historical server.

A missing receipt can mean a lost request or a pruned receipt. The [dispatcher](rust/server/src/native/commands.rs) limits recovery to operations with independent duplicate protection. A retried move, opponent advance, rewind request or answer must leave the game past the submitted revision. If the check fails, the transaction rolls back. Multiplayer votes and readiness still require the original receipt on reconnect.

Online migration 22 adds `game_start_guards`. A solo start, room creation or rematch reserves a digest of the owner and request ID in the same transaction. A rollback releases it. The transient sweep retains committed digests for 24 hours, even after the original reply, guest board or room disappears. The table contains no credentials, setup choices or room links.

Without a receipt, a solo start, solo rematch or new room can retry with an unused request ID and a signed connection ID issued to the same login or guest in the last 12 hours. The shorter window ensures the guard outlives every eligible retry. An older server’s UUID alone cannot authorize a fresh deal. A solo rematch also checks the original result and branch. Clients without a connection ID can submit ordinary requests as before.

## Player profiles

Online migration 23 adds `player_rewards`. Each permanent unlock stores only an opaque owner and a reward ID. A guest keeps that owner on signup. Expiring a match or rewinding a win leaves earned rewards intact. The [game writer](rust/server/src/native/matches/rewards.rs) grants animation rewards in the winning transaction and discards pending goals on abandoned branches. Only the owner receives pending goals and awarded IDs. The table and replay show each seat's selected designs independently of either deck.

Guest games and rematches use Classic backs and standard reveals. The server ignores personal designs from old guest clients and archived seats until the player has an account. Existing games and recordings keep their original designs. Personalization and Achievements belong to the signed-in owner's profile. A visitor link never opens either panel.

Only the server holds the joint printing choices for a match. Waiting rooms publish readied identity choices and return a seat’s deck choices only to its owner. Live snapshots and recordings [filter printing codes](rust/server/src/native/matches/perspective.rs) after projecting the view. A face or an authorized decklist can disclose a design. A declaration, prompt or chat message naming a possible card cannot. The map contains no copy handles or hidden locations. Older clients can omit it.

New account deals and guest signup drop locked animations. Account saves can keep an unchanged selection from before achievements, but changing it requires ownership. The initializer also credits retained Security IV Headquarters wins. Legacy Overdrive printings in a saved account or imported from a guest at signup remain usable. A guest's old browser data cannot prove a win, so those imports never add rows to `player_rewards` or unlock animations.

Online migration 19 adds `player_cards`. A missing row means private, with every optional section off. Only a signed-in owner can change visibility, preview a draft or read the full card. [Privacy settings](rust/server/src/native/rooms/profile.rs) use a separate revision so an old tab or account save cannot silently restore a grant.

Multiplayer waiting rooms and live boards show each seated account’s selected portrait, regardless of profile audience. The server checks player or spectator access before sending a live board. It adds only catalog portrait names, never profile links, and keeps portraits out of the public room directory, saved matches, history and replays.

The profile URL carries a random 192-bit key in its fragment. Anyone with the key, including a guest, can visit. Only Public keys appear beside visible seats in multiplayer rooms or opponent names in a player’s own Recent games and Match history. The server looks up current visibility by opponent account when serving those lists, even for older matches. The match itself stores no profile link. Changing audience or replacing the link invalidates the previous key. Making a profile private clears it. Write receipts contain only the revision. The key stays with the account through a rename and is deleted with the account.

For each visitor request the [profile reader](rust/server/src/native/rooms/profile.rs) checks the current key and sharing choices in the same database snapshot as the results. It builds a separate response from the display name, approved artwork and selected sections. Each shared mode may show up to three recent outcomes with side and finish. Visitors receive no opponent names or identities, match IDs, dates, replays, decks or private puzzle editions. Solo progress omits daily activity. Public puzzle stats are per edition. Profile access never grants seat or replay access. Changes apply to subsequent reads. They cannot recall copies already delivered.

## Player puzzles

The [official puzzle catalog](PUZZLES.md#catalog-and-saves) is read-only for the runtime. The browser library receives authored intel, hints, insights and search card IDs. Only a trusted author login can import into the catalog. A puzzle export includes the full setup and winning line. It excludes player data.

[Migration 14](rust/database/sql/puzzle_author.sql) keeps drafts and their live editions in `puzzle_drafts`, separate from the official catalog. Only a signed-in owner can edit, record, publish or delete a draft. JSON imports create a private draft with a fresh server-assigned ID. Downloads contain hidden cards and solution lines. The server validates card inventories, move descriptions and bounded conditions, then replays every solution before sharing. Only the author’s simulation returns the full board for testing conditions. Library listings omit the scripts and solver playback uses the solver’s perspective. Accounts can own up to 100 drafts. The game never executes player-supplied code.

A public edition lists the author's display name. An unlisted edition requires its owner or a random 256-bit key to open a new game. Treat the entire link as a secret. The key stays in the URL fragment and the owner's database row. It can appear in clipboard or browser history. The server omits it from listings, matches and request receipts.

Changing visibility invalidates any previous secret key. Replacing an edition, withdrawing it or deleting it closes access to new players. A community attempt keeps the verified puzzle and author in `native_matches.data` until recording cleanup. A historical recording can contain its original edition and author in the authenticated archive. Neither copy grants access to the draft or other players’ attempts. Treat [community puzzle checks](PUZZLES.md#checking-community-puzzles-before-an-upgrade) as private because the definitions include hidden cards and solutions.

## NetrunnerDB and RetekiDB links

The workshop imports published lists and shared decks through the [NetrunnerDB public API](https://netrunnerdb.com/api/2.0/doc). It also accepts published [RetekiDB lists](REBOOT.md#sharing-reboot-decks). Only an explicit import makes a request. The [browser](ui/deckExchange.ts) constructs the HTTPS endpoint from a validated route and ID, drops query parameters and fragments, omits credentials and referrers, and rejects redirects. Neither service needs server egress or account integration.

Keep the [page connection policy](rust/assets/src/lib.rs) aligned with the importer. The allowed public API prefixes are `/api/2.0/public/decklist/` and `/api/2.0/public/deck/` on `netrunnerdb.com`, and only `/api/2.0/public/decklist/` on `nrdb.reteki.fun`. Players can still paste a list or import a file if a provider is unreachable.

## Admin access

The initializer creates `admin_accounts` and the `admin_reports` view. Keep administrator membership separate from database ownership and schema maintenance.

All accounts default to **player**. To grant **admin**, use the database owner or another trusted operator login in the game schema. Replace the example address with the account’s verified, lower-case email. Confirm the account first. A display name can change hands. For the default local database, open a private SQL prompt with `cd game && ./postgres run psql -X`.

```sql
SELECT username, created FROM accounts WHERE email = 'admin@example.org';

INSERT INTO admin_accounts (owner)
SELECT owner FROM accounts WHERE email = 'admin@example.org'
ON CONFLICT DO NOTHING;

SELECT a.username FROM accounts a JOIN admin_accounts USING (owner)
WHERE a.email = 'admin@example.org';
```

Check that the last query returns the intended account. Refresh the game and open **Home → Admin** or `/admin`. Membership follows the account across renames. The production runtime can read membership. Only operators can change it. To revoke access, run the following and verify the membership query returns no rows.

```sql
DELETE FROM admin_accounts WHERE owner = (
  SELECT owner FROM accounts WHERE email = 'admin@example.org'
);
```

The server checks the session and current membership for each privileged command and live board delivery. Revocation blocks subsequent reads and updates, including over an existing socket. It cannot recover data already delivered. Protect administrator sessions and revoke them too if compromised.

The [dashboard](README.md#admin-dashboard) shows account names and match histories, private reports, and both sides of retained recordings and live games. It includes private, solo and guest games, regardless of spectator or replay settings. **Watch live** in the dashboard uses a separate read-only subscription. It grants no seat, chat or sharing permissions, emits no arrival or departure, and stays out of the roster and count. Ordinary spectator links still follow the room policy, including for an administrator.

## Private bug reports

For email notifications, set `BUG_REPORT_EMAIL=support@traceseven.net` on the game container alongside its existing Resend configuration. `EMAIL_FROM` selects the sender (`accounts@mail.traceseven.net` in production). `BUG_REPORT_EMAIL` selects the inbox for reports. Leaving it unset keeps reports in **Admin → Reports** without emailing them. The Kubernetes Deployment and Secret references are managed in the [home infrastructure project](https://github.com/PenguinToast/penguintoast-infrastructure/tree/main/infrastructure/trace7/kubernetes).

Online migration 13 creates `bug_report_mail`. When notifications are enabled, submission saves the report and queues its email in the same transaction. Delivery retries use the same report number as the Resend idempotency key. If Resend cannot confirm acceptance, retries stop before its 24-hour deduplication window expires. The saved report remains available in **Admin → Reports**. Before resending an unconfirmed report manually, check the support inbox and Resend activity for its number.

To check delivery, submit a report from a test account and match its number in the support inbox and **Admin → Reports**. Open **Reply** in the support inbox and confirm that the recipient is the test account's verified email. Reports from accounts without a verified address omit the reply address. Use the number to look up the full board context privately in the game.

Use **Admin → Reports** to inspect open or closed reports. **Reported move** opens the recorded position with hidden cards visible. **Close report** sets the resolution time and keeps the report in the inbox. The runtime keeps the original submission and quota grants on `bug_reports`. The updatable `admin_reports` view allows reading the inbox and changing only `resolved_at`. Players can submit up to 10 per rolling 24 hours. Treat descriptions as untrusted plain text.

For private triage, list receipt numbers and reported positions without returning descriptions, player identities or hidden cards. Reports without a linked position have null step and revision fields. Open **Reported move** in the authenticated dashboard to inspect the board.

```sql
SELECT id, created_at,
       context #>> '{position,step}' AS reported_step,
       context #>> '{position,revision}' AS reported_revision
FROM admin_reports
WHERE resolved_at IS NULL
ORDER BY created_at DESC, id DESC;
```

Mark a report resolved by its receipt number.

```sql
UPDATE admin_reports SET resolved_at = now()
WHERE id = 'TS-REPLACE_WITH_RECEIPT' AND resolved_at IS NULL;
```

A linked report preserves the available recorded path across future rewinds without copying the board or extending replay retention. For a [previously pinned branch](rust/server/src/native/reports/pinned.sql) missing from a converted game, the server checks the original deal, seat owners, report markers and expiry before allowing an administrator to see the archived position. Positions discarded before submission or migration may be unavailable. The inbox retains reports until an operator deletes them. A reporter hash links the report to the current account name and history. Keep reports and linked positions private, including when filing issues elsewhere.

## Open decklists

Multiplayer defaults to closed lists. An open room requires both seats to acknowledge the setting with their current viewing policy when they ready up. Only the two players receive opposing starting counts when the match begins. Every Skirmish player receives the bot’s starting counts. The server sends a sorted map of card IDs to quantities, without the custom deck name, deck order or private locations. The inspector derives locations from cards identified in the player’s current view. The setting grants no extra access to spectators, saved replays or lobby visitors.

## Live pointers

In **Create room → In-game sharing**, **Live pointers** is on by default unless the host previously turned it off. Both seats acknowledge the policy at Ready, including on rematches. An older room or client that omits the setting cannot enable sharing or erase a previously saved choice. Public pointing can reveal intent, even before either player takes an action.

The [relay](rust/server/src/native/pointers.rs) derives the side from an authenticated seat. It accepts only the current match revision, a server or installed card handle common to the board views, and integer percentages within that target. A facedown slot can be marked. The card’s identity, hand positions, prompt choices and raw screen coordinates are excluded. Only the opponent and authorized live spectators subscribed to that table receive updates. Spectators never publish pointers, even in a full-information view.

Pointer traffic is temporary and has separate limits from game commands. It does not update the lobby clock, save a move or enter a recording. The [relay](rust/server/src/native/registry.rs) only reaches sockets on the same replica. Players and spectators on different replicas may miss pointers until they reconnect to the same one.

## Live spectators

The creation form starts with public seats. A successful creation saves the host’s settings on their account, including hidden-card sharing and independent seat and viewing choices. It stores no room name, invite or viewing key in those preferences. Existing rooms and invitations keep their policies. Legacy requests that omit both seat and viewing permissions still create invite-only rooms with viewing off.

The host chooses a viewing policy for ordinary spectators when creating a room. [Admin viewing](#admin-access) is independent of this policy. Both seats must accept it when they ready up. Watching requires the same server access as playing. Viewers cannot act, vote, inspect rewind requests or open seat replays.

- **No one** disables the spectator feed.
- **By link** requires a separate spectator link. A new waiting room issues a random, watch-only token. Only seated players can copy it. Opening it never returns a private player's invite. This room link also works for a rematch. It changes if a player leaves the waiting room and expires when viewing or the room closes. A public listing or a seat invite alone cannot unlock this feed. Older invite-only rooms retain their original shared invitation.
- **Anyone** lets signed-in players watch from the directory. This is the initial choice. Invite-only seats always keep their seat invitation out of the listing.

All three viewing choices work with either seat policy. For older saved setups the last remembered audience applies to both. If it conflicts with the saved hidden-card permission, the form clears that permission. Older servers reject requests in the new format and cannot grant spectators access using a restricted room's public listing.

The server records a public view and log with their own event numbering. Both hands, decklists, draw order, unrevealed cards and private choices stay hidden. Public reveals and access titles known to both players can appear in the log.

Players and authorized spectators share room chat before the deal. **In-game sharing → Spectator chat** defaults to on. When disabled, only seats can read or send messages during play, including when someone watches with a full-info link. A viewer needs an active subscription to send messages. The server checks their access on each send and update. Messages are excluded from recordings and match-specific permissions end when viewing closes or the players accept a rematch.

**Cards spectators can see** defaults to **Public cards only**. **Full info by separate link** gives the seats a separate secret link. **Full info for anyone** also grants full access from the lobby without a key. This requires public viewing and both seats must explicitly approve the wider audience before the deal. The public cards link still opens the redacted perspective. The server validates each perspective request independently. A match ID or perspective parameter alone cannot unlock a link-only game.

Full access reveals either player’s perspective or both hands, unrevealed cards, decks in draw order and private game events together. Anyone receiving a forwarded full-info link can use it. Seat accounts cannot spectate their own game, but a second account or a trusted observer could relay hidden information. Leave full information off for competitive play.

The directory counts each signed-in viewer once per room or match across tabs and replicas. Only players receive the roster. People with chat access can see live arrival and departure notices, including display names. These notices stay out of saved messages and replays. Presence uses PostgreSQL notifications and may take a few seconds to settle after a server exits unexpectedly.

Share watch links privately. Watch links carry the room viewing token or the match ID and any access key in the URL fragment and over the game socket. Private watch keys stay out of table and replay paths. They can still appear in browser history, clipboard history and screenshots. The server stores public-card and full-information keys with the match and excludes them from lobby listings and viewer snapshots.

Either player can revoke full information from **Room settings**. This closes full access through the lobby and the link simultaneously. Either player can also close all viewing in a new room. Older public rooms retain their original public viewing policy. Each update and log request checks the current permissions. Closing a feed stops further access across replicas. It cannot erase information already seen, including on a branch the players later rewind. A match link can still show the final board until access closes or both players agree to a rematch. Rematches use new match links and require fresh consent.

## Replay links

The `accounts.auto_share_replay` setting controls [sharing with an opponent at a multiplayer finish](REPLAY.md#access-after-a-game). A missing setting defaults to sharing. The separate column protects an opt-out during profile updates by older clients. Sharing with an opponent creates no public link.

For a completed match, a [replay link](rust/server/src/native/matches/links.rs) grants read-only access to one complete recorded perspective. Anyone signed in with the link can open it. Guest access is a separate opt-in. In multiplayer, each player can link only their own view. The link excludes table chat and grants no access to the live table, private log or other seat. A move in the URL only sets the starting point.

When a native match exists, it alone determines access, even if it has expired. For a [historical recording](rust/server/src/native/matches/legacy/sharing.rs), the server starts with the original signed grants. Changes lock that archive row and replace the active grant set in `replay_links`. Revoking the final grant preserves the branch with no keys, so the original key stays revoked. A link never allows a recipient to change the stored view or obtain a seat’s private statistics.

Keep the fragment key private. It can appear in browser and clipboard history. The server checks the key, audience, branch, recorded view and expiry on each open. Changing the audience or perspective replaces the key. Revocation prevents new opens. Players can keep a copy of any recording they have already received.

## Operating safely

There is no built-in MFA, extensive compromised-password database, account moderation or distributed denial-of-service protection. For a private beta, restrict the entire origin through an identity-aware gateway with MFA or a private network. Even with registration closed, shipped art, audio and the application bundle are public unless the proxy limits access. Review rights to distribute these assets before public launch.

Keep the OS, proxy, runtime, PostgreSQL and locked dependencies patched. Monitor error rates, sign-in refusals, memory, disk space and restarts. Use access logs that omit request URLs, headers and bodies. Never log cookies, invite links, credentials, raw messages or snapshots. Review [WebSocket security guidance](https://cheatsheetseries.owasp.org/cheatsheets/WebSocket_Security_Cheat_Sheet.html) when changing the proxy or protocol.

Registration claims the guest seat in the same transaction as creation of the account. Old guest credentials lose access while the account exists. Before manually deleting an account, retire its seats, matches and receipts so a copied guest credential cannot regain access. Keep the release runner isolated and verify the deployed role bindings, image digest, migration grants and proxy headers independently.

Private hands, chat, account data and decision labels can remain in the database. Rewinds can leave private data in retained branches, including positions pinned by reports. Expired recordings can remain in immutable archives and backups. Protect and encrypt backups, exclude session and email-verification rows, and restrict restore access. Rotate the Google cookie-signing secret before reopening a restored database. If compromise is suspected, disconnect the proxy, stop the game server to close live sockets, preserve evidence privately, invalidate sessions and rotate affected credentials before reopening. Restoring an old backup can also restore old passwords, recovery keys, revoked watch links and earlier profile sharing settings.
