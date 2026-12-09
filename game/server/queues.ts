import { setImmediate } from 'node:timers/promises'
import { isMainThread } from 'node:worker_threads'
import type { QueueWork } from './telemetry.ts'
import { archiveYield } from './tracing.ts'
import { report } from './validation.ts'

// Each lane owns one PostgreSQL connection. A job never waits here for
// another frame on its socket. Transport enforces that order before submit.
const tails = { game: Promise.resolve(), archive: Promise.resolve() }
let liveJobs = 0
let resumeArchive: (() => void) | undefined

export function scheduleJob(work: QueueWork, run: () => Promise<void>) {
  if (work === 'archive') return tails.archive = tails.archive.then(run).catch(report)
  liveJobs++
  return tails.game = tails.game.then(run).catch(report).finally(() => {
    if (--liveJobs === 0) resumeArchive?.()
  })
}

export async function drainQueues() {
  await Promise.all(Object.values(tails))
}

// Give live commands time to finish several SQL round trips between slices
// of CPU-heavy projection. The timeout guarantees progress even under load.
export function archiveSlice() {
  // The dedicated archive thread has no competing gameplay or socket work.
  if (!isMainThread) return
  let until = performance.now() + 3
  return async () => {
    const start = performance.now()
    if (start < until) return
    await setImmediate()
    if (liveJobs) await new Promise<void>(resolve => {
      function resume() {
        clearTimeout(timer)
        resumeArchive = undefined
        resolve()
      }
      const timer = setTimeout(resume, 12)
      resumeArchive = resume
    })
    const end = performance.now()
    archiveYield(end - start)
    until = end + 3
  }
}
