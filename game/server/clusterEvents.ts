import { createHash } from 'node:crypto'
import pg from 'pg'
import type { ChatEvent } from '../protocol.ts'
import type { Match } from './model.ts'
import { spectatorPresence } from './spectatorPresence.ts'

export function clusterChannel(schema: string, topic: 'account' | 'game') {
  // LISTEN identifiers are limited to 63 bytes, and cannot be parameters.
  return 'netrunner_' + topic + '_' + createHash('sha256').update(schema).digest('hex').slice(0, 40)
}

type Change = {
  privateTo?: string; renamed?: boolean; reopened?: boolean; rooms?: boolean; starting?: string; match?: string; seats?: string[]
  lobbyChat?: boolean; roomChat?: string[]; spectatorRoom?: string; presenceOnly?: boolean
  roomEvent?: ChatEvent; audienceEvent?: ChatEvent; sync?: boolean
}

export async function clusterEvents(game: pg.Client, onChange: (change: Change) => void,
  connectionString = process.env.DATABASE_URL) {
  const { rows: [runtime] } = await game.query('SELECT current_schema() AS schema, pg_backend_pid() AS pid')
  const channel = clusterChannel(runtime.schema, 'game')
  // Presence locks live on the listener's session. A pod that loses that
  // session restarts; otherwise it could keep sockets with invisible seats.
  const listener = new pg.Client({ connectionString })
  listener.on('error', () => {
    console.error('PostgreSQL game event connection lost. Restart to restore presence and snapshots.')
    process.exit(1)
  })
  await listener.connect()
  const { rows: [self] } = await listener.query('SELECT pg_backend_pid() AS pid')
  listener.on('notification', message => {
    if (message.channel !== channel || message.processId === runtime.pid || message.processId === self.pid) return
    try {
      const event = JSON.parse(message.payload ?? '')
      if (event && typeof event === 'object' && (!event.match ||
        (typeof event.match === 'string' && Array.isArray(event.seats)))) onChange(event)
    } catch { /* Ignore malformed notices from other database sessions. */ }
  })
  await listener.query('LISTEN ' + channel)
  const audience = await spectatorPresence(listener, channel + '_watch', self.pid,
    (audienceEvent, sync) => onChange({ audienceEvent, sync }))

  const leases = new Map<object, Promise<string | undefined>>()
  const legacySlots = 8
  function slotKey(owner: string, slot: number) {
    return createHash('sha256').update(channel + '\0presence\0' + owner + '\0' + slot)
      .digest().readBigInt64BE().toString()
  }
  const notify = (db: pg.Client, event: Change) => db.query('SELECT pg_notify($1, $2)', [channel, JSON.stringify(event)])
  async function acquire(owner: string) {
    // New pods can all share slot zero. During an upgrade, an old pod may
    // hold it exclusively. Use another key its presence reader recognizes.
    for (let slot = 0; slot < legacySlots; slot++) {
      const key = slotKey(owner, slot)
      if ((await listener.query('SELECT pg_try_advisory_lock_shared($1::bigint) AS ok', [key])).rows[0].ok)
        return key
    }
  }
  return {
    audience,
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
    async present(owners: Iterable<string>) {
      const slots = new Map<string, string>()
      for (const owner of new Set(owners)) {
        for (let i = 0; i < legacySlots; i++) slots.set(slotKey(owner, i), owner)
      }
      const online = new Set(['AI'])
      if (!slots.size) return online
      const { rows } = await listener.query<{ key: string }>(`
        SELECT ((classid::bigint << 32) | objid::bigint)::text AS key FROM pg_locks
         WHERE locktype = 'advisory' AND granted AND objsubid = 1
           AND database = (SELECT oid FROM pg_database WHERE datname = current_database())
           AND ((classid::bigint << 32) | objid::bigint) = ANY($1::bigint[])`, [[...slots.keys()]])
      for (const { key } of rows) online.add(slots.get(key)!)
      return online
    },
    // Call inside the command transaction. PostgreSQL delivers this only
    // after commit, even if the originating pod dies before sending a reply.
    changed(db: pg.Client, { match, rooms, reopened, privateTo, lobbyChat, roomChat, spectatorRoom, roomEvent }:
      Pick<Change, 'rooms' | 'reopened' | 'privateTo' | 'lobbyChat' | 'roomChat' | 'spectatorRoom' | 'roomEvent'> & { match?: Match }) {
      return notify(db, { privateTo, reopened, rooms, lobbyChat, roomChat, spectatorRoom, roomEvent, starting: rooms && !match?.winner ? match?.room : undefined,
        match: match?.id, seats: privateTo ? [privateTo] : match && [match.seats.corp.owner, match.seats.runner.owner] })
    },
    async close() {
      await audience.update([])
      await listener.end()
    },
  }
}
