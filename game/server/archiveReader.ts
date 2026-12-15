import { DatabaseError } from 'pg'
import { isAdmin } from './adminRole.ts'
import { archivePolicy, handleArchiveCommand, type ArchiveConnection, type ArchiveOperation } from './archiveCommands.ts'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { compressReplay, matchHistory } from './history.ts'
import { matchArchive } from './matchArchive.ts'
import { matchQueries } from './matchQueries.ts'
import { recoverTotals, type Backfill } from './scorecards.ts'
import { validSession, type SocketIdentity } from './session.ts'
import { openArchive } from './storage.ts'
import { annotateCommand, traceException, traceStep, traceSync } from './tracing.ts'
import { check, Invalid, report, type Fields } from './validation.ts'

export type ArchiveRequest = {
  op: ArchiveOperation
  wire: string
  player: SocketIdentity & ArchiveConnection
}
export type ArchiveResponse =
  | { status: 'ok'; raw: string; size: number }
  | { status: 'session' | 'admin' }
  | { status: 'invalid'; reason: ConstructorParameters<typeof Invalid>[0] }
  | { status: 'error'; kind: 'database' | 'internal' }

type Measurement = Parameters<GameplayTelemetry['reconstruction']>
// Only reply is for the socket. The write-back contains both seats.
export type ArchiveResult = { reply: ArchiveResponse; measurements: Measurement[]; backfill?: Backfill }

// The archive queue runs one read at a time. Never return unmasked positions,
// PostgreSQL errors or live engine objects across the worker boundary.
export function archiveReader() {
  let measurements: Measurement[] | undefined
  async function connect(metrics: boolean) {
    const db = await openArchive()
    db.on('error', error => {
      if (reader?.db === db) reader = undefined
      report(error)
      void db.end().catch(report)
    })
    const history = matchHistory(db, metrics ? { reconstruction(...args) { measurements?.push(args) } } : undefined)
    return { db, store: { ...history, ...matchQueries(db), archive: matchArchive(db) } }
  }
  let reader: Awaited<ReturnType<typeof connect>> | undefined

  async function execute({ op, wire, player }: ArchiveRequest, metrics: boolean): Promise<Omit<ArchiveResult, 'measurements'>> {
    try {
      // Transport validated the bounded JSON frame. Passing its text avoids
      // structured-cloning arbitrary, potentially deeply nested input.
      const fields: Fields = JSON.parse(wire)
      check(fields.op === op, 'Unknown request')
      const { admin } = archivePolicy(op, !player.user)
      const { db, store } = reader ??= await connect(metrics)
      const reply = await store.read(async () => {
        if (!await traceStep('ws.authorize', () => validSession(db, player))) return 'session' as const
        if (admin && (!player.user || !await isAdmin(db, player.owner))) return 'admin' as const
        return traceStep('ws.dispatch', () => handleArchiveCommand(db, store, op, fields, player))
      })
      if (typeof reply === 'string') return { reply: { status: reply } }
      // Compression and wire encoding need no database transaction.
      const value = reply.gzipReplay ? await traceStep('ws.compress', () => compressReplay(reply.gzipReplay!)) : reply.value ?? null
      const response = traceSync<ArchiveResponse>('ws.encode', () => {
        const raw = JSON.stringify({ id: fields.id, value: reply.bookmark === undefined ? value : { replay: value, bookmark: reply.bookmark } })
        return { status: 'ok', raw, size: Buffer.byteLength(raw) }
      })
      return { reply: response, backfill: reply.backfill }
    } catch (error) {
      traceException(error)
      if (error instanceof Invalid && error.rejection) annotateCommand({ rejection: error.rejection })
      if (error instanceof Invalid) return { reply: { status: 'invalid', reason: error.detail ?? error.message } }
      report(error)
      return { reply: { status: 'error', kind: error instanceof DatabaseError ? 'database' : 'internal' } }
    }
  }

  return {
    async open(metrics: boolean) { reader ??= await connect(metrics) },
    async backfill(id: string, metrics: boolean) {
      const { db, store } = reader ??= await connect(metrics)
      return store.read(() => recoverTotals(db, id))
    },
    async run(request: ArchiveRequest, metrics: boolean): Promise<ArchiveResult> {
      // A reader owns one connection and its history caches. Never
      // let a concurrent request inherit its transaction or measurements.
      if (measurements) throw Error('Concurrent archive read')
      measurements = []
      try {
        return { ...await execute(request, metrics), measurements }
      } finally {
        measurements = undefined
      }
    },
    async close() { await reader?.db.end() },
  }
}
