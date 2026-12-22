import { Worker, isMainThread } from 'node:worker_threads'

// Kill only the first archive worker, either during startup or while
// awaiting the first read. A replacement must run the real reader.
if (isMainThread) {
  const send = Worker.prototype.postMessage
  let reader: Worker | undefined
  Worker.prototype.postMessage = function (job, transfer) {
    if (job?.start === true) {
      reader = this
      if (process.env.TEST_ARCHIVE_EXIT_ON_START !== '1') return send.call(this, job, transfer)
    }
    if (this !== reader) return send.call(this, job, transfer)
    Worker.prototype.postMessage = send
    void this.terminate()
  }
}
