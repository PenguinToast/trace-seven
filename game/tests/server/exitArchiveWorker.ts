// Only the first worker fails. A replacement must use the real archive reader.
const RuntimeWorker = Worker
globalThis.Worker = class extends RuntimeWorker {
  constructor() {
    const code = process.env.TEST_ARCHIVE_EXIT_ON_START === '1' ? 'process.exit(1)' : `
      self.onmessage = ({ data }) => {
        if (data?.start === true) self.postMessage('ready')
        else process.exit(1)
      }
    `
    super(URL.createObjectURL(new Blob([code], { type: 'text/javascript' })))
    globalThis.Worker = RuntimeWorker
  }
}
