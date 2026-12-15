import type { Client } from 'pg'
import { profileArt } from '../appearance.ts'
import { sides, tableName, type Snapshot } from '../protocol.ts'
import { clusterChannel } from './clusterEvents.ts'
import { seat, seatOwners, type RoomProfile, type Match, type Room } from './model.ts'

function rename(table: Room | Match, owner: string, name: string) {
  const side = seat(table, owner)
  if (!side) return
  const player = table.seats[side]!
  if (player.namesTable) table.title = tableName(name)
  player.name = name
}

// Called under the account lock. A concurrent ready can turn a waiting room
// into a match, so lock waiting rooms first, then active matches and their
// attached rooms in the same order as a game command. Keep finished history
// intact. Notifications are delivered only on commit.
export async function renameLiveSeats(db: Client, schema: string, owner: string, name: string) {
  const channel = clusterChannel(schema, 'game')
  const waiting = await db.query(`SELECT data FROM rooms WHERE data::json->>'match' IS NULL AND
    (data::json#>>'{seats,corp,owner}'=$1 OR data::json#>>'{seats,runner,owner}'=$1)
    ORDER BY id FOR UPDATE`, [owner])
  async function updateRoom(room: Room) {
    rename(room, owner, name)
    await db.query('UPDATE rooms SET data=$2 WHERE id=$1', [room.id, JSON.stringify(room)])
  }
  for (const row of waiting.rows) await updateRoom(JSON.parse(row.data))
  const active = await db.query(`SELECT data FROM matches WHERE (c=$1 OR r=$1)
    AND data::json->>'winner' IS NULL AND data::json->>'room' IS NOT NULL
    AND coalesce((data::json->>'openExpiresAt')::bigint > $2, true) ORDER BY id FOR UPDATE`, [owner, Date.now()])
  for (const row of active.rows) {
    const m: Match = JSON.parse(row.data)
    rename(m, owner, name)
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [m.id, JSON.stringify(m)])
    const room = await db.query("SELECT data FROM rooms WHERE id=$1 AND data::json->>'match'=$2 FOR UPDATE", [m.room, m.id])
    if (room.rowCount) await updateRoom(JSON.parse(room.rows[0].data))
    await db.query('SELECT pg_notify($1,$2)', [channel, JSON.stringify({
      match: m.id, seats: [m.seats.corp.owner, m.seats.runner.owner], renamed: true,
    })])
  }
  if (waiting.rowCount || active.rowCount) await db.query('SELECT pg_notify($1,$2)', [channel, JSON.stringify({ rooms: true })])
}

// A rematch or a rewind can bring a historical name back into play.
export async function refreshSeatNames(db: Client, tables: (Room | Match)[], profiles?: Map<string, RoomProfile>) {
  const owners = new Set(tables.flatMap(t => Object.values(t.seats).filter(s => s.account).map(s => s.owner)))
  if (!owners.size) return
  // Only names may be persisted. Directory refreshes avoid reading large
  // account saves for seats already in play.
  const waiting = profiles && seatOwners(tables.filter((t): t is Room => 'private' in t && !t.match))
  const sql = profiles
    ? `SELECT a.owner, username, link_key,
        CASE WHEN a.owner=ANY($2::text[]) THEN a.profile::json->>'portrait' END AS portrait
      FROM accounts a LEFT JOIN player_cards c
      ON c.owner=a.owner AND c.privacy->>'audience'='public' WHERE a.owner=ANY($1::text[])`
    : 'SELECT owner, username FROM accounts WHERE owner=ANY($1::text[])'
  const { rows } = await db.query(sql, waiting ? [[...owners], waiting] : [[...owners]])
  if (profiles) for (const row of rows) profiles.set(row.owner, {
    profileKey: row.link_key ?? undefined, portrait: profileArt(row).portrait,
  })
  const names = new Map(rows.map(row => [row.owner, row.username]))
  for (const table of tables) {
    for (const player of Object.values(table.seats)) {
      const name = names.get(player.owner)
      if (name && player.name !== name) rename(table, player.owner, name)
    }
  }
}

// Keep artwork out of match storage, history and replays. A cold board
// reads both seats together. Reads and invalidations share the game queue
// on each replica, even when nobody is currently connected.
export function livePortraits(db: Client) {
  const cache = new Map<string, string>()
  function lookup(m: Match) {
    const accounts = m.room && !m.winner ? sides.filter(side => m.seats[side].account) : []
    const missing = accounts.map(side => m.seats[side].owner).filter(owner => !cache.has(owner))
    const portraits: Snapshot['portraits'] = accounts.length
      ? Object.fromEntries(accounts.map(side => [side, cache.get(m.seats[side].owner)])) : undefined
    return { missing, portraits }
  }
  async function get(m: Match): Promise<Snapshot['portraits']> {
    const { missing, portraits } = lookup(m)
    if (!missing.length) return portraits
    const { rows } = await db.query(
      "SELECT owner, profile::json->>'portrait' AS portrait FROM accounts WHERE owner=ANY($1::text[])", [missing])
    for (const row of rows) cache.set(row.owner, profileArt(row).portrait)
    const result = lookup(m).portraits
    while (cache.size > 1024) cache.delete(cache.keys().next().value!)
    return result
  }
  return { get, lookup, invalidate: (owner: string) => cache.delete(owner) }
}
