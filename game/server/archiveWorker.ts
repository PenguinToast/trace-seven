import { archiveReader, type ArchiveRequest } from './archiveReader.ts'
import { captureWorkerTrace } from './tracing.ts'

const reader = archiveReader()
self.onmessage = async ({ data }: MessageEvent<ArchiveRequest | null>) => {
  if (!data) {
    await reader.close()
    process.exit(0)
  }
  // Only the main thread samples and exports. The payload is already JSON
  // so cloning the reply can't traverse thousands of boards on that thread.
  self.postMessage(await captureWorkerTrace(data.trace, () => reader.run(data)))
}
