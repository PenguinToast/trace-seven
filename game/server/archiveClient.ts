import { archiveReader, type ArchiveRequest } from './archiveReader.ts'
import { annotateCommand, attachWorkerTrace, type WorkerTrace } from './tracing.ts'

type Result = Awaited<ReturnType<ReturnType<typeof archiveReader>['run']>>
type Response = { result: Result; trace?: WorkerTrace }

// Only the head of the bounded archive queue crosses the thread boundary.
// The other jobs remain on the main thread where closed sockets are skipped.
export function archiveClient() {
  const inline = process.env.GAME_ARCHIVE_WORKER === '0' ? archiveReader() : undefined
  let worker: Worker | undefined
  let busy = false
  function start() {
    const options = { name: 'trace7-archive', smol: true }
    const current = new Worker(new URL('./archiveWorker.ts', import.meta.url).href, options)
    current.addEventListener('close', () => {
      if (worker === current) worker = undefined
    })
    return current
  }
  async function send(request: ArchiveRequest) {
    const current = worker ??= start()
    let timedOut = false
    try {
      const { result, trace } = await new Promise<Response>((resolve, reject) => {
        function cleanup() {
          clearTimeout(timer)
          current.onmessage = current.onerror = null
          current.removeEventListener('close', failed)
        }
        function failed() {
          cleanup()
          worker = undefined
          current.terminate()
          reject(Error('Archive worker unavailable'))
        }
        const timer = setTimeout(() => { timedOut = true; failed() }, 60_000)
        current.onmessage = ({ data }) => { cleanup(); resolve(data) }
        current.onerror = failed
        current.addEventListener('close', failed)
        try { current.postMessage(request) } catch { failed() }
      })
      attachWorkerTrace(trace)
      return result
    } catch (error) {
      annotateCommand({ archive_failure: timedOut ? 'timeout' : 'unavailable' })
      throw error
    }
  }

  return {
    async run(request: ArchiveRequest) {
      // Never replace a pending reply handler with another player's.
      if (busy) throw Error('Concurrent archive request')
      busy = true
      try {
        annotateCommand({ archive_executor: inline ? 'inline' : 'worker' })
        return await (inline ? inline.run(request) : send(request))
      } finally {
        busy = false
      }
    },
    async close() {
      if (inline) return inline.close()
      const current = worker
      if (!current) return
      await new Promise<void>(resolve => {
        current.addEventListener('close', () => resolve(), { once: true })
        current.postMessage(null)
      })
    },
  }
}
