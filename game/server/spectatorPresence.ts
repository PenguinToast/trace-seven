import type { Client } from 'pg'
import type { ChatEvent } from '../protocol.ts'
import type { PlayerConnection } from './commands.ts'

type Viewer = { owner: string; name: string; room?: string; match?: string }
type Notice = Viewer & { joined: boolean; at: number; sync?: boolean }
type Member = { viewer: Viewer; nodes: Set<number> }

// One membership per account and table on each listener. Only the first
// and last local tabs announce themselves, even when a viewer changes perspective.
export async function spectatorPresence(db: Client, channel: string, self: number,
  changed: (event: ChatEvent, sync: boolean) => void) {
  const tables = new Map<string, Map<string, Member>>()
  let local = new Map<string, Viewer>()

  function receive(node: number, { joined, at, sync, ...viewer }: Notice) {
    const id = viewer.match ?? viewer.room!
    const audience = tables.get(id) ?? new Map<string, Member>()
    const member = audience.get(viewer.owner) ?? { viewer, nodes: new Set<number>() }
    if (joined) {
      const first = !member.nodes.size
      member.nodes.add(node)
      audience.set(viewer.owner, member)
      tables.set(id, audience)
      if (!first) return
    } else {
      if (!member.nodes.delete(node) || member.nodes.size) return
      audience.delete(viewer.owner)
      if (!audience.size) tables.delete(id)
    }
    const { room, match, name } = viewer
    changed({ room, match, name, joined, at }, !!sync)
  }
  async function announce(notices: Notice[]) {
    if (notices.length) await db.query('SELECT pg_notify($1, payload) FROM unnest($2::text[]) AS payload',
      [channel, notices.map(notice => JSON.stringify(notice))])
  }
  // A newly started replica asks existing listeners for their current
  // memberships. Repeated replies are idempotent and never replay joins.
  db.on('notification', message => {
    if (message.channel !== channel || message.processId === self) return
    if (message.payload === '?') {
      void announce([...local.values()].map(v => ({ ...v, joined: true, at: Date.now(), sync: true })))
        .catch(() => console.error('Could not synchronize spectator presence.'))
      return
    }
    try {
      const notice: Notice = JSON.parse(message.payload ?? '')
      if (notice?.owner && (notice.match || notice.room)) receive(message.processId, notice)
    } catch { /* Ignore malformed notifications. */ }
  })
  await db.query('LISTEN ' + channel)
  await db.query("SELECT pg_notify($1, '?')", [channel])

  return {
    names(id: string) {
      const audience = tables.get(id)
      return audience && [...audience.values()].map(m => m.viewer.name).sort()
    },
    async update(connections: Iterable<PlayerConnection>, seated?: { room: string; owners: Set<string> }) {
      const next = new Map<string, Viewer>()
      for (const { owner, user: name, following, spectatorRoom } of connections) {
        if (!name) continue
        if (following) next.set(following.match + owner, { owner, name, match: following.match })
        if (spectatorRoom) next.set(spectatorRoom.room + owner, { owner, name, room: spectatorRoom.room })
      }
      const updates: Notice[] = []
      const at = Date.now()
      for (const [key, v] of local) if (!next.has(key)) {
        // Taking a seat already has a chat event. Carry the reason with
        // the removal so even a late listener only refreshes its roster.
        const sync = seated && v.room === seated.room && seated.owners.has(v.owner)
        updates.push({ ...v, joined: false, at, sync })
      }
      for (const [key, v] of next) if (!local.has(key)) updates.push({ ...v, joined: true, at })
      local = next
      for (const update of updates) receive(self, update)
      await announce(updates)
    },
    // A crashed pod cannot send departures. Its PostgreSQL listener dies
    // with it, so the regular presence check can retire its remaining tabs.
    async prune() {
      const nodes = new Set<number>()
      for (const audience of tables.values()) for (const { nodes: sources } of audience.values())
        for (const pid of sources) if (pid !== self) nodes.add(pid)
      if (!nodes.size) return
      const { rows } = await db.query('SELECT pid FROM pg_stat_activity WHERE pid=ANY($1::int[])', [[...nodes]])
      for (const row of rows) nodes.delete(row.pid)
      if (!nodes.size) return
      for (const audience of tables.values()) for (const { viewer, nodes: sources } of audience.values())
        for (const pid of sources) if (nodes.has(pid)) receive(pid, { ...viewer, joined: false, at: Date.now() })
    },
  }
}
