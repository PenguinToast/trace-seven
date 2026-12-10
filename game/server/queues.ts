import { setImmediate } from 'node:timers/promises'
import { isMainThread } from 'node:worker_threads'
import { report } from './validation.ts'

export const queueWork = ['command', 'bot', 'cluster', 'presence', 'maintenance', 'archive'] as const
export type QueueWork = (typeof queueWork)[number]
export type QueueJob = QueueWork | 'archiveMaintenance'

export function queueLane(job: QueueJob) {
  return job === 'archive' || job === 'archiveMaintenance' ? 'archive' : 'game'
}

// Each lane owns one PostgreSQL connection. A job never waits here for
// another frame on its socket. Transport enforces that order before submit.
const tails = { game: Promise.resolve(), archive: Promise.resolve() }
let liveJobs = 0
let resumeArchive: (() => void) | undefined

export function scheduleJob(work: QueueJob, run: () => Promise<void>) {
  if (queueLane(work) === 'archive') return tails.archive = tails.archive.then(run).catch(report)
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
export function archiveSlice(onYield: (ms: number) => void) {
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
    onYield(end - start)
    until = end + 3
  }
}
