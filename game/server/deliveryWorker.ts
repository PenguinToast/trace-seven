import { report } from './validation.ts'

export const deliveryPollMs = 30_000
export function deliveryWorker(next: () => Promise<boolean>) {
  let running: Promise<void> | undefined
  let stopping = false
  let pending = false
  async function drain() {
    while (!stopping) {
      pending = false
      if (!await next() && !pending) return
    }
  }
  function wake() {
    if (stopping) return
    // A commit during the last queue read needs another read even if
    // that snapshot was empty.
    if (running) pending = true
    else running = drain().catch(report).finally(() => {
      running = undefined
      if (pending) wake()
    })
  }
  const timer = setInterval(wake, deliveryPollMs).unref()
  wake()
  return {
    wake,
    async close() {
      stopping = true
      clearInterval(timer)
      await running
    },
  }
}
