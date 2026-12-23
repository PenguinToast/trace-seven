import type { WorkerJob, WorkerReply } from './archiveClient.ts'
import { archiveReader } from './archiveReader.ts'
import { captureWorkerTrace } from './tracing.ts'
import { report } from './validation.ts'

const reader = archiveReader()
self.onmessage = async ({ data }: MessageEvent<WorkerJob | null>) => {
  if (data === null) {
    await reader.close()
    process.exit(0)
  }
  if ('start' in data) {
    try { await reader.open(data.metrics) }
    catch (error) {
      report(error)
      process.exit(1)
    }
    self.postMessage('ready' satisfies WorkerReply)
    return
  }
  if ('backfill' in data) {
    const backfill = await reader.backfill(data.backfill, data.metrics).catch(error => {
      report(error)
      // Distinguish a failed scan from an already saved or expired match.
      return 'failed' as const
    })
    self.postMessage({ backfill } satisfies WorkerReply)
    return
  }
  // Only the main thread samples and exports. The payload is already JSON
  // so cloning the reply can't traverse thousands of boards on that thread.
  const reply: WorkerReply = await captureWorkerTrace(data.trace, () => reader.run(data.request, data.metrics))
  self.postMessage(reply)
}
