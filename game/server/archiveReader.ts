import { DatabaseError } from 'pg'
import { isAdmin } from './adminRole.ts'
import { handleArchiveCommand, type ArchiveConnection } from './archiveCommands.ts'
import type { Operation } from './commands.ts'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { compressReplay, matchHistory } from './history.ts'
import { matchQueries } from './matchQueries.ts'
import { validSession, type SocketIdentity } from './session.ts'
import { openArchive } from './storage.ts'
import { traceStep, traceSync } from './tracing.ts'
import { Invalid, report, type Fields } from './validation.ts'

export type ArchiveRequest = {
  op: Operation; admin: boolean; wire: string
  player: SocketIdentity & ArchiveConnection
  trace: boolean; metrics: boolean
}
type Measurement = Parameters<GameplayTelemetry['reconstruction']>

// The archive queue runs one read at a time. Never return unmasked positions,
// PostgreSQL errors or live engine objects across the worker boundary.
export function archiveReader() {
  let measurements: Measurement[] = []
  async function connect(metrics: boolean) {
    const db = await openArchive()
    db.on('error', error => {
      if (reader?.db === db) reader = undefined
      report(error)
      void db.end().catch(report)
    })
    const history = matchHistory(db, metrics ? { reconstruction(...args) { measurements.push(args) } } : undefined)
    return { db, store: { ...history, ...matchQueries(db) } }
  }
  let reader: Awaited<ReturnType<typeof connect>> | undefined

  async function execute({ op, admin, wire, player, metrics }: ArchiveRequest) {
    try {
      // Transport validated the bounded JSON frame. Passing its text avoids
      // structured-cloning arbitrary, potentially deeply nested input.
      const fields: Fields = JSON.parse(wire)
      const { db, store } = reader ??= await connect(metrics)
      const reply = await store.read(async () => {
        if (!await traceStep('ws.authorize', () => validSession(db, player))) return 'session' as const
        if (admin && (!player.user || !await isAdmin(db, player.owner))) return 'admin' as const
        return traceStep('ws.dispatch', () => handleArchiveCommand(db, store, op, fields, player))
      })
      if (typeof reply === 'string') return { status: reply } as const
      // Compression and wire encoding need no database transaction.
      const value = reply.gzipReplay ? await traceStep('ws.compress', () => compressReplay(reply.gzipReplay!)) : reply.value ?? null
      return traceSync('ws.encode', () => {
        const raw = JSON.stringify({ id: fields.id, value: reply.bookmark === undefined ? value : { replay: value, bookmark: reply.bookmark } })
        return { status: 'ok', raw, size: Buffer.byteLength(raw) } as const
      })
    } catch (error) {
      if (error instanceof Invalid) return { status: 'invalid', reason: error.detail ?? error.message } as const
      report(error)
      return { status: 'error', kind: error instanceof DatabaseError ? 'database' : 'internal' } as const
    }
  }

  return {
    async run(request: ArchiveRequest) {
      measurements = []
      return { reply: await execute(request), measurements }
    },
    async close() { await reader?.db.end() },
  }
}
