import { Worker } from 'node:worker_threads'
import { archiveReader, type ArchiveRequest, type ArchiveResult } from './archiveReader.ts'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import type { Backfill } from './scorecards.ts'
import { annotateCommand, attachWorkerTrace, tracingActive, type WorkerTrace } from './tracing.ts'

export type WorkerJob = { metrics: boolean } & ({ start: true } | { request: ArchiveRequest; trace: boolean } | { backfill: string })
export type WorkerReply = 'ready' | { result: ArchiveResult; trace?: WorkerTrace } | { backfill: Backfill | undefined | 'failed' }

// Only the head of the bounded archive queue crosses the thread boundary.
// The other jobs remain on the main thread where closed sockets are skipped.
export async function archiveClient(gameplay?: Pick<GameplayTelemetry, 'reconstruction'>) {
  const inline = process.env.GAME_ARCHIVE_WORKER === '0' ? archiveReader() : undefined
  let worker: Worker | undefined
  let pending: Promise<unknown> | undefined
  let closing: Promise<void> | undefined

  function start() {
    const current = new Worker(new URL('./archiveWorker.ts', import.meta.url), { name: 'trace7-archive' })
    // A worker can also fail between jobs. Clear it before the next
    // dispatch, even when there is no outstanding promise to reject.
    function discard() {
      if (worker === current) worker = undefined
    }
    current.on('error', discard)
    current.once('exit', discard)
    return current
  }

  function exchange(job: WorkerJob) {
    let failure: 'unavailable' | 'timeout' = 'unavailable'
    return new Promise<WorkerReply>((resolve, reject) => {
      const current = worker ??= start()
      function cleanup() {
        clearTimeout(timer)
        current.off('message', received)
        current.off('error', failed)
        current.off('messageerror', failed)
        current.off('exit', failed)
      }
      function received(data: WorkerReply) {
        cleanup()
        resolve(data)
      }
      function failed() {
        cleanup()
        if (worker === current) worker = undefined
        void current.terminate()
        reject(Error(failure === 'timeout' ? 'Archive worker timed out' : 'Archive worker unavailable'))
      }
      const timer = setTimeout(() => { failure = 'timeout'; failed() }, 'start' in job ? 15_000 : 60_000)
      current.once('message', received)
      current.once('error', failed)
      current.once('messageerror', failed)
      current.once('exit', failed)
      try { current.postMessage(job) } catch { failed() }
    }).catch(error => {
      // Worker events aren't on the command's async chain.
      annotateCommand({ archive_failure: failure })
      throw error
    })
  }

  async function send(request: ArchiveRequest) {
    const reply = await exchange({ request, trace: tracingActive(), metrics: !!gameplay })
    if (reply === 'ready' || !('result' in reply)) throw Error('Unexpected archive worker reply')
    attachWorkerTrace(reply.trace)
    return reply.result
  }

  async function close() {
    await pending?.catch(() => {})
    if (inline) return inline.close()
    const current = worker
    if (!current) return
    await new Promise<void>(resolve => {
      current.once('exit', () => resolve())
      current.postMessage(null)
    })
  }

  // Only initial startup gates traffic. A replacement still opens its reader
  // on the next archive job without interrupting gameplay.
  if (!inline && await exchange({ start: true, metrics: !!gameplay }) !== 'ready')
    throw Error('Archive worker did not initialize')

  // Both player requests and maintenance use the same read-only connection.
  async function exclusive<T>(run: () => Promise<T>) {
    if (closing || pending) throw Error('Archive reader unavailable')
    const job = pending = run()
    try { return await job } finally { pending = undefined }
  }
  return {
    backfill(id: string) {
      return exclusive(async () => {
        if (inline) return inline.backfill(id, !!gameplay)
        const reply = await exchange({ backfill: id, metrics: !!gameplay })
        if (reply === 'ready' || 'result' in reply) throw Error('Unexpected archive worker reply')
        if (reply.backfill === 'failed') throw Error('Scorecard recovery failed')
        return reply.backfill
      })
    },
    run(request: ArchiveRequest) {
      return exclusive(async () => {
        annotateCommand({ archive_executor: inline ? 'inline' : 'worker' })
        const { reply, measurements, backfill } = await (inline ? inline.run(request, !!gameplay) : send(request))
        for (const sample of measurements) gameplay?.reconstruction(...sample)
        return { reply, backfill }
      })
    },
    close() { return closing ??= close() },
  }
}
