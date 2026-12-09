import type { WorkerRead, WorkerReply } from './archiveClient.ts'
import { archiveReader } from './archiveReader.ts'
import { captureWorkerTrace } from './tracing.ts'

const reader = archiveReader()
self.onmessage = async ({ data }: MessageEvent<WorkerRead | null>) => {
  if (data === null) {
    await reader.close()
    process.exit(0)
  }
  // Only the main thread samples and exports. The payload is already JSON
  // so cloning the reply can't traverse thousands of boards on that thread.
  const reply: WorkerReply = await captureWorkerTrace(data.trace, () => reader.run(data.request, data.metrics))
  self.postMessage(reply)
}
