// Preload in a disposable server. Exit the first worker before it can reply.
const RuntimeWorker = Worker
globalThis.Worker = class extends RuntimeWorker {
  constructor() {
    super(URL.createObjectURL(new Blob(['process.exit(1)'], { type: 'text/javascript' })))
    globalThis.Worker = RuntimeWorker
  }
}
