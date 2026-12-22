import { createHash } from 'node:crypto'
import type pg from 'pg'
import { connectPrimary } from './primary.ts'
import type { ChatEvent } from '../protocol.ts'
import type { Match } from './model.ts'
import type { RoomUpdates } from './rooms.ts'
import { spectatorPresence } from './spectatorPresence.ts'

export function clusterChannel(schema: string, topic: 'account' | 'game') {
  // LISTEN identifiers are limited to 63 bytes, and cannot be parameters.
  return 'netrunner_' + topic + '_' + createHash('sha256').update(schema).digest('hex').slice(0, 40)
}

function presenceKey(channel: string, owner: string) {
  // Keep the shared key stable across replicas, including the original slot-zero suffix.
  return createHash('sha256').update(channel + '\0presence\0' + owner + '\0' + '0')
    .digest().readBigInt64BE().toString()
}

// Only the listener owns leases. Both the lobby and the read-only archive
// can see the current leases across replicas without acquiring one.
export async function presentOwners(db: pg.Client, channel: string, owners: Iterable<string>) {
  const accounts = new Map<string, string>()
  for (const owner of new Set(owners)) accounts.set(presenceKey(channel, owner), owner)
  const online = new Set(['AI'])
  if (!accounts.size) return online
  const { rows } = await db.query<{ key: string }>(`
    SELECT ((classid::bigint << 32) | objid::bigint)::text AS key FROM pg_locks
     WHERE locktype = 'advisory' AND mode = 'ShareLock' AND granted AND objsubid = 1
       AND database = (SELECT oid FROM pg_database WHERE datname = current_database())
       AND ((classid::bigint << 32) | objid::bigint) = ANY($1::bigint[])`, [[...accounts.keys()]])
  for (const { key } of rows) online.add(accounts.get(key)!)
  return online
}

export type GameUpdates = RoomUpdates & {
  privateTo?: string; reopened?: boolean; match?: Match; lobbyChat?: boolean
}

// Replicas receive routing hints only. They read private state and check
// permissions themselves. Never put a command result or board in NOTIFY.
export type Change = Omit<GameUpdates, 'match'> & {
  renamed?: boolean; match?: string; seats?: string[]
  presenceOnly?: boolean; portraitOwner?: string
  audienceEvent?: ChatEvent; sync?: boolean
}

export async function clusterEvents(game: pg.Client, onChange: (change: Change) => void,
  connectionString = process.env.DATABASE_URL, lost = () => process.exit(1)) {
  const { rows: [runtime] } = await game.query('SELECT current_schema() AS schema, pg_backend_pid() AS pid')
  const channel = clusterChannel(runtime.schema, 'game')
  // Presence locks live on the listener's session. A pod that loses that
  // session restarts; otherwise it could keep sockets with invisible seats.
  const listener = await connectPrimary(connectionString)
  listener.on('error', lost)
  const { rows: [self] } = await listener.query('SELECT pg_backend_pid() AS pid')
  listener.on('notification', message => {
    if (message.channel !== channel || message.processId === runtime.pid || message.processId === self.pid) return
    try {
      const event = JSON.parse(message.payload ?? '')
      // Native writes use another PostgreSQL connection. Local publication
      // runs on the ordered command queue before acknowledging the request.
      if (event?.publisher === runtime.pid) return
      if (event && typeof event === 'object' && (!event.match ||
        (typeof event.match === 'string' && Array.isArray(event.seats)))) onChange(event)
    } catch { /* Ignore malformed notices from other database sessions. */ }
  })
  await listener.query('LISTEN ' + channel)
  const audience = await spectatorPresence(listener, channel + '_watch', self.pid,
    (audienceEvent, sync) => onChange({ audienceEvent, sync }))

  const leases = new Map<object, Promise<string | undefined>>()
  const notify = (db: pg.Client, event: Change) => db.query('SELECT pg_notify($1, $2)', [channel, JSON.stringify(event)])
  async function acquire(owner: string) {
    const key = presenceKey(channel, owner)
    const { rows } = await listener.query('SELECT pg_try_advisory_lock_shared($1::bigint) AS ok', [key])
    return rows[0].ok ? key : undefined
  }
  return {
    audience, channel, publisher: runtime.pid as number,
    // Single-statement background jobs can share the autocommit listener.
    // Never open a transaction here (it would stall LISTEN and presence).
    background: { query: listener.query.bind(listener) },
    async join(connection: object, owner: string) {
      if (leases.has(connection)) throw Error('Connection already has a presence lease')
      // PostgreSQL counts repeated acquisitions by the same session. Balance
      // exactly one acquisition/release per socket, including concurrent tabs.
      const lease = acquire(owner)
      leases.set(connection, lease)
      let key
      try {
        key = await lease
      } finally {
        if (!key && leases.get(connection) === lease) leases.delete(connection)
      }
      if (!key) return false
      await notify(listener, { rooms: true, presenceOnly: true })
      return true
    },
    async leave(connection: object) {
      const lease = leases.get(connection)
      if (!lease) return
      leases.delete(connection)
      const key = await lease
      if (!key) return
      await listener.query('SELECT pg_advisory_unlock_shared($1::bigint)', [key])
      await notify(listener, { rooms: true, presenceOnly: true })
    },
    present: (owners: Iterable<string>) => presentOwners(listener, channel, owners),
    // Call inside the command transaction. PostgreSQL delivers this only
    // after commit, even if the originating pod dies before sending a reply.
    changed(db: pg.Client, { match, rooms, activityOnly, starting, reopened, privateTo, lobbyChat, roomChat, spectatorRoom, roomEvent, seatedOwner, expiredRooms }:
      GameUpdates) {
      return notify(db, { privateTo, reopened, rooms, activityOnly, starting, lobbyChat, roomChat, spectatorRoom, roomEvent, seatedOwner, expiredRooms,
        match: match?.id, seats: privateTo ? [privateTo] : match && [match.seats.corp.owner, match.seats.runner.owner] })
    },
    async close() {
      await audience.update([])
      await listener.end()
    },
  }
}
