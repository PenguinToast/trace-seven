import { archiveReader, type ArchiveRequest, type ArchiveResult } from './archiveReader.ts'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { annotateCommand, attachWorkerTrace, tracingActive, type WorkerTrace } from './tracing.ts'

export type WorkerRead = { request: ArchiveRequest; trace: boolean; metrics: boolean }
export type WorkerReply = { result: ArchiveResult; trace?: WorkerTrace }

// Only the head of the bounded archive queue crosses the thread boundary.
// The other jobs remain on the main thread where closed sockets are skipped.
export function archiveClient(gameplay?: Pick<GameplayTelemetry, 'reconstruction'>) {
  const inline = process.env.GAME_ARCHIVE_WORKER === '0' ? archiveReader() : undefined
  let worker: Worker | undefined
  let pending: Promise<ArchiveResult> | undefined
  let closing: Promise<void> | undefined

  function start() {
    const options = { name: 'trace7-archive', smol: true }
    const current = new Worker(new URL('./archiveWorker.ts', import.meta.url).href, options)
    current.addEventListener('close', () => {
      if (worker === current) worker = undefined
    })
    return current
  }

  async function send(request: ArchiveRequest) {
    let failure: 'unavailable' | 'timeout' = 'unavailable'
    const job: WorkerRead = { request, trace: tracingActive(), metrics: !!gameplay }
    const { result, trace } = await new Promise<WorkerReply>((resolve, reject) => {
      const current = worker ??= start()
      function cleanup() {
        clearTimeout(timer)
        current.onmessage = current.onerror = current.onmessageerror = null
        current.removeEventListener('close', failed)
      }
      function failed() {
        cleanup()
        if (worker === current) worker = undefined
        current.terminate()
        reject(Error('Archive worker unavailable'))
      }
      const timer = setTimeout(() => { failure = 'timeout'; failed() }, 60_000)
      current.onmessage = ({ data }) => { cleanup(); resolve(data) }
      current.onerror = current.onmessageerror = failed
      current.addEventListener('close', failed)
      try { current.postMessage(job) } catch { failed() }
    }).catch(error => {
      // Worker events aren't on the command's async chain.
      annotateCommand({ archive_failure: failure })
      throw error
    })
    attachWorkerTrace(trace)
    return result
  }

  async function close() {
    await pending?.catch(() => {})
    if (inline) return inline.close()
    const current = worker
    if (!current) return
    await new Promise<void>(resolve => {
      current.addEventListener('close', () => resolve(), { once: true })
      current.postMessage(null)
    })
  }

  return {
    async run(request: ArchiveRequest) {
      // Never replace a pending reply handler with another player's.
      if (closing || pending) throw Error('Archive reader unavailable')
      annotateCommand({ archive_executor: inline ? 'inline' : 'worker' })
      try {
        pending = inline ? inline.run(request, !!gameplay) : send(request)
        const { reply, measurements } = await pending
        for (const sample of measurements) gameplay?.reconstruction(...sample)
        return reply
      } finally {
        pending = undefined
      }
    },
    close() { return closing ??= close() },
  }
}
